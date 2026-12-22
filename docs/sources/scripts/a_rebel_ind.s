module a_rebel_ind;

CArmy *a_rebel_plunder::wait_for_completion(long hArmy); 

void main(long hArmy)
{
  do {
    CArmy   *pArmy;
    long    bGoalUpdated;
    long    hTarget;

    //Sleep a while
    this->Sleep(GetRangedRnd(5000, 20000));  
    
    //Getting the pointer
    pArmy = HMO(hArmy); 
    if (!pArmy) 
      break;
    
    //Update rebel goal
    bGoalUpdated = UpdateGoal(pArmy);
    if (bGoalUpdated) 
      break;

  }while (777);
};